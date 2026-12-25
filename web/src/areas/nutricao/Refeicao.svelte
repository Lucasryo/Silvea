<script lang="ts">
  import { tick } from 'svelte';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { lista } from '../../nucleo/texto';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import { escreve } from '../numero';
  import AchaComida from './AchaComida.svelte';
  import { despensa, medidas, type Mesa } from './mesa.svelte';
  import { comMedida, comQuanto, emGramas, escreveQuanto, GRAMAS, leQuanto, MACROS, medidaNo, porHora, quantoDe } from './regra';
  import type { Alimento, Item, Refeicao } from './tipos';

  interface Props { m: Mesa; r: Refeicao; vez: string; onvez: (id: string) => void; ontrocas?: ((r: Refeicao, i: Item, de: Origem) => void) | undefined; onmedida: (r: Refeicao, i: Item, de: Origem) => void; onreceita: (id: string | null, nome: string, refeicao: string, de: Origem) => void; onalimento: (nome: string, refeicao: string, de: Origem) => void }
  const { m, r, vez, onvez, ontrocas, onmedida, onreceita, onalimento }: Props = $props();
  const somaR = $derived(m.porRefeicao.get(r.id) ?? {});
  const n = (i: Item, k: string): string => {
    const x = despensa.get(i.alimento_id)?.por_100g[k];
    return x === undefined || x === null ? '' : escreve((x * i.gramas) / 100, 0);
  };
  /** O que está sendo digitado na quantidade: "1/" ainda não é número, e o campo não pode apagar. */
  let meio = $state<Record<string, string>>({});
  const campos = (): HTMLInputElement[] => [...document.querySelectorAll<HTMLInputElement>('[data-q]')];
  function foca(alvo: HTMLElement | null | undefined): void {
    alvo?.focus();
    if (alvo instanceof HTMLInputElement) alvo.select();
  }
  async function entrou(a: Alimento): Promise<void> {
    const i = m.poe(r.id, a);
    await tick();
    foca(document.querySelector<HTMLElement>(`[data-q="${i.id}"]`));
  }
  function quanto(i: Item, t: string): void {
    meio[i.id] = t;
    const q = leQuanto(t);
    if (q) m.mudaItem(r.id, i.id, (x) => comQuanto(x, despensa.get(x.alimento_id), q));
  }
  function tira(i: Item): void {
    const volta = m.tira(r.id, i.id);
    avisos.mostra(`${i.nome.split(',')[0]} saiu de ${r.nome.toLowerCase()}`, volta);
    foca(document.querySelector<HTMLElement>(`[data-acha="${r.id}"]`));
  }
  async function tecla(e: KeyboardEvent, i: Item): Promise<void> {
    if (e.key === 'Enter') foca(document.querySelector<HTMLElement>(`[data-acha="${r.id}"]`));
    else if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      m.anda(r.id, i.id, e.key === 'ArrowUp' ? -1 : 1);
      await tick();
      return foca(document.querySelector<HTMLElement>(`[data-q="${i.id}"]`));
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      const l = campos();
      foca(l[l.indexOf(e.currentTarget as HTMLInputElement) + (e.key === 'ArrowUp' ? -1 : 1)]);
    } else if (e.key === 'Backspace' && (e.ctrlKey || e.metaKey)) tira(i);
    else return;
    e.preventDefault();
  }
  function hora(t: string): void {
    const d = t.replace(/\D/g, '').padStart(t.includes(':') ? 0 : t.length <= 2 ? 0 : 4, '0');
    const h = d.length <= 2 ? Number(d) : Number(d.slice(0, 2)), min = d.length <= 2 ? 0 : Number(d.slice(2, 4));
    const v = !t.trim() ? null : h < 24 && min < 60 ? `${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}` : r.hora;
    m.mexe(() => (m.refeicoes = porHora(m.refeicoes.map((x) => (x.id === r.id ? { ...x, hora: v } : x)))));
  }
  const aviso = (i: Item): string => {
    const l = m.p?.avisos?.filter((a) => a.item_id === i.id) ?? [];
    return l.length ? `Tem ${lista([...new Set(l.map((a) => a.por.toLowerCase()))])}. Na ficha: alergia a ${lista([...new Set(l.map((a) => a.alergia.toLowerCase()))])}` : '';
  };
</script>

<tbody class={{ acesa: vez === r.id }} onpointerenter={() => onvez(r.id)} onpointerleave={() => onvez('')}>
  <tr class="cab">
    <th scope="rowgroup" colspan="2">
      <div class="quem">{#if m.edita}<input class="hora" aria-label="Hora de {r.nome}" value={r.hora ?? ''} placeholder="hora" inputmode="numeric" maxlength="5" onchange={(e) => { hora(e.currentTarget.value); e.currentTarget.value = r.hora ?? ''; }} /><input class="titulo" aria-label="Nome da refeição" value={r.nome} maxlength="60" oninput={(e) => m.muda(r.id, { nome: e.currentTarget.value })} />{:else}<span class="hora">{r.hora ?? ''}</span><span class="titulo">{r.nome}</span>{/if}</div>
    </th>
    <td class="g"></td>
    <td class="k">{escreve(somaR['kcal'] ?? 0, 0)}</td>{#each MACROS as [k] (k)}<td class="n">{escreve(somaR[k] ?? 0, 0)}</td>{/each}
    <td class="acoes">{#if m.edita}<button class="bt so solto" aria-label="Tirar {r.nome}" title="Tirar a refeição" onclick={() => { const antes = m.refeicoes; m.mexe(() => (m.refeicoes = antes.filter((x) => x.id !== r.id))); avisos.mostra(`${r.nome} saiu do plano`, () => m.mexe(() => (m.refeicoes = antes))); }}><Icone nome="lixo" /></button>{/if}</td>
  </tr>
  {#each r.itens as i (i.id)}
    {const a = $derived(despensa.get(i.alimento_id))}{const bate = $derived(aviso(i))}
    <tr class="item">
      <th scope="row"><span class="nome">{i.nome}{#if a?.receita || a?.grupo === 'Receitas da clínica'}<button class="bt link" onclick={(e) => onreceita(i.alimento_id, '', r.id, origemDe(e))}>Ver a receita</button>{/if}</span>
        {#if i.trocas.length}<small>ou {i.trocas.map((t) => `${quantoDe(t)} de ${t.nome.split(',').slice(0, 2).join(',').toLowerCase()}`).join(', ou ')}</small>{/if}
        {#if bate}<small class="bate">{bate}</small>{/if}</th>
      <td class="q">{#if m.edita}<span class="dupla"><input data-q={i.id} aria-label="Quanto de {i.nome}" inputmode="decimal" autocomplete="off" value={meio[i.id] ?? (i.medida ? escreveQuanto(i.quantidade ?? 1) : escreve(i.gramas, 0))} oninput={(e) => quanto(i, e.currentTarget.value)} onfocus={(e) => e.currentTarget.select()} onblur={() => delete meio[i.id]} onkeydown={(e) => tecla(e, i)} />
          <select aria-label="Medida de {i.nome}" value={i.medida ?? GRAMAS} onchange={(e) => { const v = e.currentTarget.value; if (v === 'nova') { e.currentTarget.value = i.medida ?? GRAMAS; onmedida(r, i, origemDe(e)); } else m.mudaItem(r.id, i.id, (x) => comMedida(x, a, v)); }}>{#each medidas(i) as x (x.nome)}<option value={x.nome}>{medidaNo(i.medida === x.nome ? (i.quantidade ?? 1) : 1, x.nome)}</option>{/each}<option value={GRAMAS}>gramas</option><option value="nova">Outra medida</option></select></span>{:else}{quantoDe(i)}{/if}</td>
      <!-- Dois ovos sem medida caseira viram dois gramas, e ninguém percebe pela soma. --><td class={['g', { pouco: !i.medida && i.gramas < 5 }]}>{i.medida ? emGramas(i.gramas) : i.gramas < 5 ? `só ${emGramas(i.gramas)}` : ''}</td>
      <td class="k">{n(i, 'kcal')}</td>{#each MACROS as [k] (k)}<td class="n">{n(i, k)}</td>{/each}
      <td class="acoes">{#if m.edita}{#if ontrocas}<button class="bt solto" onclick={(e) => ontrocas(r, i, origemDe(e))}>Trocas</button>{/if}<button class="bt so solto" aria-label="Tirar {i.nome}" title="Tirar" onclick={() => tira(i)}><Icone nome="x" /></button>{/if}</td>
    </tr>
  {/each}
  {#if m.edita}
    <tr class="pe"><td colspan="3"><AchaComida nome="Pôr alimento em {r.nome}" marca={r.id} onescolhe={entrou} onsobe={() => { const l = r.itens.at(-1); if (l) foca(document.querySelector<HTMLElement>(`[data-q="${l.id}"]`)); }} onnovo={(q, t, de) => (q === 'receita' ? onreceita(null, t, r.id, de) : onalimento(t, r.id, de))} /></td>
      <td colspan="5"><input class="nota" aria-label="{ontrocas ? 'Recado' : 'Anotação'} de {r.nome}" value={r.nota ?? ''} maxlength="300" placeholder={ontrocas ? 'Recado para quem vai comer' : 'Onde, com quem, com que fome'} oninput={(e) => m.muda(r.id, { nota: e.currentTarget.value || null })} /></td></tr>
  {:else if r.nota}<tr class="pe"><td colspan="8" class="lida">{r.nota}</td></tr>{/if}
</tbody>

<style>
  .g.pouco {
    color: var(--atencao);
    font-weight: 550;
  }
  tbody {
    border-top: 1px solid var(--linha-forte);
  }
  th {
    font-weight: 400;
    text-align: left;
  }
  td,
  th {
    padding: 0 6px;
  }
  .cab {
    height: 44px;
  }
  .cab > * {
    font-weight: 600;
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .hora {
    width: 58px;
    color: var(--tinta-2);
    font-weight: 500;
  }
  .titulo {
    flex: 1;
    min-width: 0;
    font-size: max(var(--campo), 15px);
    font-weight: 600;
  }
  input:not([data-q]),
  select {
    height: var(--alvo);
    padding: 0 7px;
    border: 1px solid transparent;
    border-radius: var(--r-p);
    background: none;
  }
  input:hover,
  select:hover {
    background: var(--nevoa);
  }
  input:focus,
  select:focus {
    outline: none;
    border-color: var(--tinta);
    background: var(--papel);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .hora:is(input),
  .titulo:is(input) {
    margin-left: -7px;
  }
  .item {
    height: 40px;
  }
  .item > * {
    border-top: 1px solid var(--linha);
  }
  .item:hover,
  .item:focus-within {
    background: var(--nevoa);
  }
  .item th {
    padding-left: 60px;
  }
  .nome {
    font-weight: 500;
  }
  .nome .bt {
    margin-left: 10px;
    font-size: 13px;
  }
  small {
    display: block;
    padding-bottom: 4px;
    color: var(--tinta-2);
    font-size: 12.5px;
    line-height: 1.35;
  }
  .bate {
    color: var(--atencao);
    font-weight: 600;
  }
  .dupla {
    display: grid;
    grid-template-columns: 58px minmax(0, 1fr);
    gap: 4px;
  }
  .dupla input {
    height: var(--alvo);
    padding: 0 8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    background: var(--papel);
    font-weight: 600;
    text-align: right;
  }
  select {
    width: 100%;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .g,
  .k,
  .n {
    text-align: right;
    white-space: nowrap;
  }
  .g {
    color: var(--tinta-3);
    font-size: 13px;
  }
  .item .n {
    color: var(--tinta-2);
  }
  .acoes .bt {
    vertical-align: middle;
  }
  .acoes {
    text-align: right;
    white-space: nowrap;
  }
  .acoes .bt {
    color: var(--tinta-2);
    padding: 0 8px;
  }
  .acoes .bt.so {
    padding: 0;
  }
  @media (hover: hover) {
    .acoes .bt {
      opacity: 0;
      transition: opacity 140ms;
    }
    tr:hover .acoes .bt,
    tr:focus-within .acoes .bt {
      opacity: 1;
    }
  }
  .pe {
    height: 42px;
  }
  .pe > * {
    border-top: 1px solid var(--linha);
  }
  .pe td:first-child {
    padding-left: 50px;
  }
  .nota {
    width: 100%;
  }
  .nota::placeholder {
    color: var(--tinta-3);
  }
  .lida {
    color: var(--tinta-2);
    font-style: normal;
  }
  .acesa .cab {
    background: var(--suave);
  }
  @container refeicoes (max-width: 860px) {
    tbody {
      display: block;
    }
    tr {
      display: grid;
      grid-template-columns: minmax(0, 1fr) 236px 84px 124px;
      align-items: center;
      height: auto;
    }
    .cab,
    .pe {
      height: auto;
    }
    .cab {
      min-height: 48px;
    }
    .cab th {
      grid-column: 1 / 3;
    }
    .g,
    .n {
      display: none;
    }
    .item {
      height: auto;
      padding: 6px 0;
      border-top: 1px solid var(--linha);
    }
    .item > * {
      border: 0;
    }
    .item .k::after,
    .cab .k::after {
      content: ' kcal';
      color: var(--tinta-3);
      font-size: 12.5px;
      font-weight: 400;
    }
    .pe {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      border-top: 1px solid var(--linha);
    }
    .pe > * {
      border: 0;
    }
  }
  @container refeicoes (max-width: 600px) {
    tr {
      grid-template-columns: minmax(0, 1fr) auto auto;
    }
    .cab th {
      grid-column: auto;
    }
    .hora {
      width: 70px;
    }
    .item {
      padding: 8px 0;
    }
    .item th {
      grid-column: 1 / -1;
      padding-left: 6px;
    }
    .pe {
      grid-template-columns: minmax(0, 1fr);
    }
    .pe td:first-child {
      padding-left: 0;
    }
  }
  @media (pointer: coarse) {
    .dupla input,
    .dupla select,
    .quem input,
    input.nota {
      height: 44px;
      font-size: 16px;
    }
  }
</style>
