<script lang="ts">
  import { tick } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { brasileiro, leLaudo, type Exame, type Lido } from './exames';

  /**
   * O resultado entra como está no laudo, uma linha por item, e cada linha vira nome, valor, unidade e faixa na hora.
   * A pessoa confere e corrige qualquer pedaço antes de guardar. Nada entra sem este olhar.
   */
  interface Props { id: Id; anexo?: { id: Id; titulo: string; feito_em: string | null } | null; onpronto: (e: Exame) => void; onvolta?: (() => void) | undefined }
  const { id, anexo = null, onpronto, onvolta }: Props = $props();
  const novo = uuid7();
  let texto = $state('');
  let itens = $state<(Lido & { k: number })[]>([]);
  // svelte-ignore state_referenced_locally
  let nome = $state(anexo?.titulo ?? '');
  // svelte-ignore state_referenced_locally
  let feito = $state(anexo?.feito_em ?? sessao.hoje);
  let lab = $state('');
  let sobra = $state<string[]>([]);
  let erro = $state('');
  let indo = $state(false);
  let k = 0;
  const poe = (l: Lido): void => void itens.push({ ...l, valor: l.valor && brasileiro(l.valor), min: l.min && brasileiro(l.min), max: l.max && brasileiro(l.max), k: k++ });
  function le(tudo: boolean): void {
    // Enquanto escreve, só as linhas terminadas viram item: a última ainda está nascendo.
    const corte = tudo ? texto.length : texto.lastIndexOf('\n') + 1;
    if (!corte || !texto.slice(0, corte).trim()) return;
    const l = leLaudo(texto.slice(0, corte));
    if (l.nome && !nome && !itens.length) nome = l.nome;
    else if (l.nome) sobra.push(l.nome);
    l.itens.forEach(poe);
    sobra.push(...l.sobra);
    texto = texto.slice(corte);
  }
  const cola = (): Promise<void> => tick().then(() => le(true));
  /** De volta ao jeito do banco: ponto de milhar some e a vírgula vira ponto. */
  const n = (t: string): string | null => (t.trim() ? (/^\d{1,3}(\.\d{3})+(,\d+)?$/.test(t.trim()) ? t.trim().replace(/\./g, '') : t.trim()).replace(',', '.') : null);
  const ruim = (x: Lido): boolean => !x.nome.trim() || (!x.valor.trim() && !x.texto.trim()) || [x.valor, x.min, x.max].some((v) => v.trim() !== '' && !/^\d+(\.\d+)?$/.test(n(v)!));
  const pode = $derived(nome.trim() !== '' && feito !== '' && itens.length > 0 && !itens.some(ruim));
  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    le(true);
    if (!pode || indo) return;
    indo = true;
    erro = '';
    try {
      onpronto(await pede<Exame>('POST', `/pacientes/${id}/exames`, { id: novo, nome: nome.trim(), feito_em: feito, laboratorio: lab.trim() || null, anexo_id: anexo?.id ?? null, itens: itens.map((x) => ({ nome: x.nome.trim(), valor: n(x.valor), texto: x.valor.trim() ? null : x.texto.trim(), unidade: x.unidade.trim() || null, faixa_min: n(x.min), faixa_max: n(x.max) })) }, { repete: true }));
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={manda}>
  <label class="campo"><span>Escreva ou cole do laudo, uma linha por item</span>
    <textarea class="entrada" rows={itens.length ? 2 : 4} placeholder={'Glicose 98 mg/dL (70 a 99)\nTSH 2,1 µUI/mL 0,4 a 4,5'} data-foco bind:value={texto} oninput={() => le(false)} onpaste={cola} onblur={() => le(true)}></textarea></label>
  {#if itens.length}
    <ul>{#each itens as x, i (x.k)}
      <li class={['surge', { ruim: ruim(x) }]}>
        <input class="nome" aria-label="Item {i + 1}" maxlength="120" bind:value={x.nome} />
        <button type="button" class="bt solto so" aria-label="Tirar {x.nome}" onclick={() => itens.splice(i, 1)}><Icone nome="x" t={16} /></button>
        <div class="linha">
          {#if x.texto && !x.valor}<input class="v largo" aria-label="Resultado de {x.nome}" maxlength="500" bind:value={x.texto} />
          {:else}<input class="v" inputmode="decimal" aria-label="Valor de {x.nome}" bind:value={x.valor} /><input class="u" aria-label="Unidade de {x.nome}" placeholder="unidade" maxlength="30" bind:value={x.unidade} />
            <span class="fx">faixa<input inputmode="decimal" aria-label="Do valor, {x.nome}" placeholder="de" bind:value={x.min} /><input inputmode="decimal" aria-label="Até o valor, {x.nome}" placeholder="até" bind:value={x.max} /></span>{/if}
        </div>
        {#if x.duvida}<p class="duvida"><Icone nome="duvida" t={15} />{x.duvida}<button type="button" class="bt link" onclick={() => (x.duvida = '')}>É isso</button><button type="button" class="bt link" onclick={() => { x.valor = x.valor.replace('.', ','); x.duvida = ''; }}>É vírgula</button></p>{/if}
      </li>
    {/each}</ul>
    {#if sobra.length}<p class="apoio">Não virou item: {sobra.slice(0, 4).join('; ')}{sobra.length > 4 ? ` e mais ${sobra.length - 4}` : ''}. <button type="button" class="bt link" onclick={() => (sobra = [])}>Tudo bem</button></p>{/if}
    <div class="duas"><label class="campo larga"><span>Nome do exame</span><input class="entrada" maxlength="120" placeholder="Hemograma" bind:value={nome} /></label><label class="campo"><span>Feito em</span><input class="entrada" type="date" max={sessao.hoje} bind:value={feito} /></label><label class="campo"><span>Laboratório</span><input class="entrada" maxlength="120" bind:value={lab} /></label></div>
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt tinta todo" disabled={indo || (!pode && !texto.trim())}>{pode ? `Guardar ${plural(itens.length, 'resultado', 'resultados')}` : itens.some(ruim) ? 'Confira o que está marcado' : itens.length && !nome.trim() ? 'Falta o nome do exame' : 'Guardar'}</button>
  {#if onvolta}<button type="button" class="bt solto todo" onclick={onvolta}>Voltar</button>{/if}
</form>

<style>
  textarea {
    resize: vertical;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li {
    display: grid;
    grid-template-columns: 1fr auto;
    padding: 6px 6px 12px 12px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  li.ruim {
    background: var(--atencao-suave);
  }
  li input {
    min-width: 0;
    min-height: 40px;
    border: 1px solid transparent;
    border-radius: var(--r-p);
    background: none;
    padding: 4px 8px;
  }
  li input:hover {
    border-color: var(--linha-forte);
  }
  li input:focus {
    outline: none;
    border-color: var(--cor);
    background: var(--folha, Canvas);
  }
  li .linha,
  .duvida {
    grid-column: 1 / -1;
  }
  li .linha {
    gap: 4px;
  }
  .nome {
    font-weight: 600;
  }
  .v {
    width: 88px;
    font-size: 16px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .v.largo {
    flex: 1;
    font-size: 14px;
  }
  .u {
    width: 84px;
    flex: 1;
    color: var(--tinta-2);
  }
  .fx {
    display: inline-flex;
    align-items: center;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fx input {
    width: 60px;
    color: var(--tinta);
  }
  .duvida {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
    color: var(--atencao);
    font-size: 13px;
  }
  .duas {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .larga {
    grid-column: 1 / -1;
  }
</style>
