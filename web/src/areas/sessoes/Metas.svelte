<script lang="ts">
  import { le, pede, recado } from '../../nucleo/api';
  import { festa } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../../nucleo/tempo';
  import { escreve } from '../numero';
  import { caminho, leValor, type Meta, type Valor } from './meta';

  /** Cada meta é uma pista: de onde saiu, onde está e aonde quer chegar. Medir de novo é um número só. */
  const { tratamento, atendimento, edita }: { tratamento: string; atendimento: string | null; edita: boolean } = $props();
  let l = $state.raw<Meta[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let mede = $state('');
  let valor = $state('');
  let quanto = $state<number | null>(null);
  let nova = $state<{ id: string; nome: string; comeco: string; alvo: string; unidade: string } | null>(null);
  $effect(() => void le<{ itens: Meta[] }>(`/tratamentos/${tratamento}/metas`).then((r) => (l = r.itens), (e: unknown) => (erro = recado(e))));
  const diz = (v: Valor | null, u: string | null): string => (v === null ? '' : typeof v === 'number' ? `${escreve(v)}${u ? (u === '°' ? '°' : ` ${u}`) : ''}` : v);
  const vivas = $derived((l ?? []).filter((m) => m.situacao !== 'deixada'));
  async function faz(f: () => Promise<Meta>): Promise<Meta | null> {
    indo = true;
    erro = '';
    try {
      const m = await f();
      l = l?.some((x) => x.id === m.id) ? l.map((x) => (x.id === m.id ? m : x)) : [...(l ?? []), m];
      mede = valor = '';
      quanto = null;
      return m;
    } catch (e) {
      erro = recado(e);
      return null;
    } finally {
      indo = false;
    }
  }
  function guarda(e: SubmitEvent, m: Meta): void {
    e.preventDefault();
    const texto = typeof m.alvo === 'string';
    const v = leValor(valor);
    if (texto ? quanto === null : typeof v !== 'number') return void (erro = texto ? 'Diga de 0 a 10 quanto do caminho já foi.' : 'Escreva o número medido.');
    void faz(() => pede<Meta>('POST', `/tratamentos/metas/${m.id}/passos`, { id: uuid7(), valor: texto ? quanto : v, ...(texto && valor.trim() && { agora: valor.trim() }), atendimento_id: atendimento }, { repete: true }));
  }
  function cria(e: SubmitEvent): void {
    e.preventDefault();
    const n = nova!, alvo = leValor(n.alvo), comeco = leValor(n.comeco);
    if (!n.nome.trim() || alvo === null) return void (erro = 'Diga o que é e aonde quer chegar.');
    if (comeco !== null && typeof comeco !== typeof alvo) return void (erro = 'O começo e o alvo são os dois em número, ou os dois em palavras.');
    void faz(() => pede<Meta>('POST', `/tratamentos/${tratamento}/metas`, { id: n.id, nome: n.nome.trim(), alvo, ...(comeco !== null && { comeco, ...(typeof comeco === 'number' && { agora: comeco }) }), unidade: typeof alvo === 'number' ? n.unidade.trim() || null : null }, { repete: true })).then((m) => m && (nova = null));
  }
  const situa = async (m: Meta, situacao: Meta['situacao']): Promise<void> => {
    const r = await faz(() => pede<Meta>('PATCH', `/tratamentos/metas/${m.id}`, { versao: m.versao, situacao }));
    if (r?.situacao === 'alcancada') festa.mostra(r.nome, `Chegou: ${diz(r.alvo, r.unidade)}`);
  };
</script>

{#if vivas.length || edita}<div class="metas">
  {#each vivas as m, k (m.id)}
    {const u = $derived(m.passos.at(-1))}
    <div class={['meta', { pronta: m.situacao === 'alcancada' }]}>
      <div class="linha larga"><b>{m.nome}</b>{#if edita && m.situacao === 'andando'}<button class="bt solto" aria-expanded={mede === m.id} onclick={() => { mede = mede === m.id ? '' : m.id; valor = ''; quanto = null; erro = ''; }}>Medir</button>{/if}</div>
      <div class="pista" role="img" aria-label="De {diz(m.comeco, m.unidade) || 'sem começo'} a {diz(m.alvo, m.unidade)}. Agora {diz(m.agora, m.unidade) || 'sem medida'}" style:--n={caminho(m)} style:--k={k}><i></i><u></u></div>
      <p class="tres"><span>{diz(m.comeco, m.unidade) || 'Sem começo'}</span><span class="agora">{diz(m.agora, m.unidade)}{u ? `, ${diaCurto(partes(u.quando, sessao.fuso).dia)}` : ''}</span><span>{diz(m.alvo, m.unidade)}</span></p>
      {#if m.chegou && m.situacao === 'andando' && edita}<p class="linha quebra chegou surge">Passou do alvo. <button class="bt" disabled={indo} onclick={() => situa(m, 'alcancada')}>Meta alcançada</button></p>{/if}
      {#if mede === m.id}
        <form class="surge pilha" onsubmit={(e) => guarda(e, m)}>
          {#if typeof m.alvo === 'string'}<div class="campo"><span>Quanto do caminho já foi, de 0 a 10</span><div class="dez">{#each { length: 11 }, n (n)}<button type="button" aria-pressed={quanto === n} onclick={() => (quanto = n)}>{n}</button>{/each}</div></div>{/if}
          <!-- svelte-ignore a11y_autofocus -->
          <div class="linha"><input class="entrada cresce" autofocus aria-label={typeof m.alvo === 'string' ? 'Como está agora, em palavras' : `Medida de hoje${m.unidade ? `, em ${m.unidade}` : ''}`} placeholder={typeof m.alvo === 'string' ? 'Como está agora, se quiser' : `Hoje${m.unidade ? `, em ${m.unidade}` : ''}`} inputmode={typeof m.alvo === 'number' ? 'decimal' : undefined} maxlength="120" autocomplete="off" bind:value={valor} /><button class="bt tinta" disabled={indo}>Guardar</button></div>
          <button type="button" class="bt solto deixa" disabled={indo} onclick={() => situa(m, 'deixada')}>Deixar esta meta</button>
        </form>
      {/if}
    </div>
  {/each}
  {#if nova}
    <form class="surge nova" onsubmit={cria}>
      <!-- svelte-ignore a11y_autofocus -->
      <label class="campo todo"><span>Meta</span><input class="entrada" autofocus maxlength="120" autocomplete="off" placeholder="Dobrar o joelho" bind:value={nova.nome} /></label>
      <label class="campo"><span>Hoje</span><input class="entrada" maxlength="120" autocomplete="off" placeholder="70" bind:value={nova.comeco} /></label>
      <label class="campo"><span>Aonde quer chegar</span><input class="entrada" maxlength="120" autocomplete="off" placeholder="120, ou em palavras" bind:value={nova.alvo} /></label>
      {#if typeof leValor(nova.alvo) === 'number'}<label class="campo surge"><span>Medida em</span><input class="entrada" maxlength="16" autocomplete="off" placeholder="°" bind:value={nova.unidade} /></label>{/if}
      <div class="linha todo"><button class="bt tinta" disabled={indo}>Pôr a meta</button><button type="button" class="bt solto" onclick={() => (nova = null)}>Desistir</button></div>
    </form>
  {:else if edita && l && vivas.length < 8}<button class="bt solto mais" onclick={() => { erro = ''; nova = { id: uuid7(), nome: '', comeco: '', alvo: '', unidade: '' }; }}>{vivas.length ? 'Outra meta' : 'Pôr uma meta que se mede'}</button>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</div>{/if}

<style>
  .metas {
    display: grid;
    gap: 12px;
    margin: 4px 0 12px;
  }
  .meta b {
    font-weight: 600;
  }
  .pista {
    position: relative;
    height: 6px;
    margin: 6px 0;
    border-radius: 3px;
    background: var(--linha);
  }
  .pista i,
  .pista u {
    position: absolute;
    top: 0;
    height: 100%;
    transition: width 520ms var(--curva), left 520ms var(--curva);
  }
  .pista i {
    left: 0;
    width: calc(var(--n) * 100%);
    border-radius: 3px;
    background: var(--cor);
    animation: anda 620ms calc(var(--k) * 60ms) var(--curva) backwards;
  }
  .pista u {
    top: -4px;
    left: calc(var(--n) * (100% - 14px));
    width: 14px;
    height: 14px;
    border: 3px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
    box-shadow: 0 0 0 1px var(--linha-forte);
  }
  .pronta .pista i,
  .pronta .pista u {
    background: var(--feito);
  }
  @keyframes anda {
    from {
      width: 0;
    }
  }
  .tres {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 10px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .tres > :last-child {
    text-align: right;
  }
  .agora {
    color: var(--tinta);
    font-weight: 550;
  }
  .chegou {
    margin-top: 6px;
  }
  form {
    margin-top: 10px;
  }
  .nova {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 10px;
    margin: 0;
  }
  .todo {
    grid-column: 1 / -1;
  }
  .dez {
    display: grid;
    grid-template-columns: repeat(11, 1fr);
    gap: 3px;
  }
  .dez button {
    min-height: var(--alvo);
    text-align: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
  }
  .dez [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
    font-weight: 600;
  }
  .mais,
  .deixa {
    justify-self: start;
    margin-left: -10px;
  }
</style>
