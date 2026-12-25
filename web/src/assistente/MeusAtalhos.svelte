<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { uuid7 } from '../nucleo/id';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { ATALHOS_MAX, LACUNA, nomeDe, PASSOS_MAX, type Atalho } from './atalhos';
  import { conversa } from './conversa.svelte';
  import { jeito } from './jeito.svelte';

  /** Os atalhos da pessoa: a lista, e a folha de criar ou mudar um. Cada pedido diz embaixo o que a Silvea entendeu. */
  const { de, frase = null, onfecha, onusa }: { de: Origem; /** Vem de uma frase da conversa: já abre na folha. */ frase?: string | null; onfecha: () => void; onusa: (a: Atalho) => void } = $props();
  type Folha = { id: string; nome: string; passos: { k: number; t: string; diz: string | null | undefined }[]; novo: boolean };
  let folha = $state<Folha | null>(null);
  let n = 0;
  const passo = (t: string): Folha['passos'][number] => ({ k: n++, t, diz: undefined });
  const campos: Record<number, HTMLTextAreaElement> = {};
  let vez = $state(0);

  function edita(a: Atalho | null, passos: string[] = ['']): void {
    folha = { id: a?.id ?? uuid7(), nome: a?.nome ?? '', passos: (a?.passos ?? passos).map(passo), novo: !jeito.v.atalhos.some((x) => x.id === a?.id) };
    vez = 0;
    for (const p of folha.passos) void confere(p);
    void tick().then(() => campos[folha?.passos[0]?.k ?? -1]?.focus());
  }
  untrack(() => frase !== null && edita(null, [frase]));

  async function confere(p: Folha['passos'][number]): Promise<void> {
    const t = p.t;
    const diz = t.trim() ? await conversa.leria(t).catch(() => null) : undefined;
    if (p.t === t) p.diz = diz;
  }
  const espera = new Map<number, ReturnType<typeof setTimeout>>();
  function mexeu(p: Folha['passos'][number]): void {
    clearTimeout(espera.get(p.k));
    espera.set(p.k, setTimeout(() => void confere(p), 300));
  }
  /** O traço entra onde está o cursor. */
  async function poeLacuna(): Promise<void> {
    const p = folha?.passos[vez];
    const c = p && campos[p.k];
    if (!p || !c) return;
    const i = c.selectionStart, f = c.selectionEnd;
    const antes = p.t.slice(0, i), depois = p.t.slice(f);
    const meio = `${antes && !/\s$/.test(antes) ? ' ' : ''}${LACUNA}${depois && !/^[\s,.?!]/.test(depois) ? ' ' : ''}`;
    p.t = antes + meio + depois;
    mexeu(p);
    await tick();
    c.focus();
    c.setSelectionRange(i + meio.length, i + meio.length);
  }
  async function mais(): Promise<void> {
    if (!folha) return;
    folha.passos.push(passo(''));
    vez = folha.passos.length - 1;
    await tick();
    campos[folha.passos[vez]!.k]?.focus();
  }
  function tira(i: number): void {
    folha!.passos.splice(i, 1);
    vez = 0;
  }
  const cheios = $derived(folha?.passos.filter((p) => p.t.trim()) ?? []);
  function guarda(): void {
    if (!folha || !cheios.length) return;
    const passos = cheios.map((p) => p.t.trim().replace(/_{2,}/g, LACUNA));
    const a: Atalho = { id: folha.id, nome: folha.nome.trim() || nomeDe(passos[0]!) || 'Atalho', passos };
    const l = jeito.v.atalhos;
    void jeito.muda({ atalhos: folha.novo ? [...l, a] : l.map((x) => (x.id === a.id ? a : x)) }, folha.novo ? `Atalho guardado. Na caixa, escreva / para usar.` : 'Atalho mudado.');
    folha = null;
  }
  const apaga = (a: Atalho): void => void jeito.muda({ atalhos: jeito.v.atalhos.filter((x) => x.id !== a.id) }, 'Atalho apagado.');
  const sobe = (a: Atalho): void => void jeito.muda({ atalhos: [a, ...jeito.v.atalhos.filter((x) => x.id !== a.id)] });
  const cabe = $derived(jeito.v.atalhos.length < ATALHOS_MAX);
</script>

{#snippet frases(l: string[])}{#each l as p, i (i)}{#if i}<i class="ponto" aria-hidden="true"></i>{/if}<span>{#each p.split(LACUNA) as t, j (j)}{#if j}<u>quem ou o que</u>{/if}{t}{/each}</span>{/each}{/snippet}

<Pop titulo={folha ? (folha.novo ? 'Atalho novo' : 'Mudar o atalho') : 'Seus atalhos'} sub={folha ? '' : 'Um toque, e a Silvea faz a sequência.'} tipo="centro" largura={520} capa="tarefa" {de} {onfecha}>
  {#snippet children(fecha)}
    {#if folha}
      <form id="folha-atalho" onsubmit={(e) => { e.preventDefault(); guarda(); }}>
        <label class="campo"><span>Nome</span><input class="entrada" maxlength="40" placeholder={nomeDe(folha.passos[0]?.t ?? '') || 'Fim do dia'} bind:value={folha.nome} /></label>
        <fieldset>
          <legend class="rotulo">{folha.passos.length > 1 ? 'Os pedidos, na ordem' : 'O que pedir'}</legend>
          {#each folha.passos as p, i (p.k)}
            <div class="passo surge">
              {#if folha.passos.length > 1}<b class="num" aria-hidden="true">{i + 1}</b>{/if}
              <div class="cresce">
                <textarea class="entrada" rows="2" maxlength="300" aria-label="Pedido {i + 1}" aria-describedby="diz-{p.k}" placeholder="Quem falta confirmar amanhã?" bind:this={campos[p.k]} bind:value={p.t} oninput={() => mexeu(p)} onfocus={() => (vez = i)}></textarea>
                <p class="miudo diz" id="diz-{p.k}" role="status">{#if p.diz}Entendi: {p.diz.toLowerCase()}{:else if p.diz === null}Esta frase eu ainda não entendo. Tente dizer com o que fazer.{/if}</p>
              </div>
              {#if folha.passos.length > 1}<button type="button" class="bt solto" aria-label="Tirar o pedido {i + 1}" onclick={() => tira(i)}>Tirar</button>{/if}
            </div>
          {/each}
        </fieldset>
        <div class="linha">
          <button type="button" class="bt" onclick={poeLacuna}>Deixar em branco para completar</button>
          {#if folha.passos.length < PASSOS_MAX}<button type="button" class="bt" onclick={mais}>Mais um pedido</button>{/if}
        </div>
        <p class="miudo">O que ficou em branco aparece como {LACUNA} e é escrito na hora: um nome, um dia, um valor.</p>
      </form>
    {:else}
      {#if jeito.v.atalhos.length}
        <ul>
          {#each jeito.v.atalhos as a, i (a.id)}
            <li>
              <button class="usa" onclick={() => { fecha(); onusa(a); }}><b>{a.nome}</b><span class="frases">{@render frases(a.passos)}</span></button>
              <span class="age">{#if i}<button class="bt solto" onclick={() => sobe(a)}>Pôr no alto</button>{/if}<button class="bt solto" onclick={() => edita(a)}>Mudar</button><button class="bt solto" onclick={() => apaga(a)}>Apagar</button></span>
            </li>
          {/each}
        </ul>
      {:else}<p class="apoio">Guarde aqui o que você pede todo dia. Pode ser um pedido só, ou até {PASSOS_MAX} em sequência.</p>{/if}
      {#if cabe && conversa.costuma.length}
        <h3>Você pede muito</h3>
        <ul>{#each conversa.costuma as x (x)}<li><span class="usa"><span class="frases">{@render frases([x])}</span></span><button class="bt" onclick={() => edita(null, [x])}>Guardar</button></li>{/each}</ul>
      {/if}
      {#if cabe && conversa.prontos.length}
        <h3>Prontos para usar</h3>
        <ul>{#each conversa.prontos as a (a.id)}<li><button class="usa" onclick={() => { fecha(); onusa(a); }}><b>{a.nome}</b><span class="frases">{@render frases(a.passos)}</span></button><button class="bt" onclick={() => edita(a)}>Guardar</button></li>{/each}</ul>
      {/if}
    {/if}
  {/snippet}
  {#snippet pe()}
    {#if folha}
      {#if cheios.length > 1}<span class="miudo cresce">{plural(cheios.length, 'pedido', 'pedidos')}, um depois do outro</span>{/if}
      <button class="bt solto" onclick={() => (folha = null)}>Voltar</button><button class="bt tinta" form="folha-atalho" disabled={!cheios.length}>Guardar</button>
    {:else}<button class="bt tinta" disabled={!cabe} onclick={() => edita(null)}>Criar atalho</button>{/if}
  {/snippet}
</Pop>

<style>
  form,
  fieldset {
    display: grid;
    gap: 14px;
    min-width: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 6px;
  }
  .passo {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .passo .cresce {
    min-width: 0;
  }
  .num {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-top: 10px;
    border-radius: 50%;
    background: var(--bandeja);
    font-size: 12.5px;
  }
  textarea {
    display: block;
    resize: none;
  }
  .diz {
    min-height: 20px;
    padding: 3px 2px 0;
  }
  .linha {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  h3 {
    margin: 20px 0 4px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
  }
  li {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border-bottom: 0;
  }
  .usa {
    flex: 1;
    min-width: 0;
    min-height: var(--alvo);
    padding: 6px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  button.usa:hover,
  li:hover:has(.age) .usa {
    background: var(--bandeja);
  }
  .usa b {
    display: block;
    font-weight: 600;
  }
  .frases {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
  }
  .ponto {
    display: inline-block;
    width: 4px;
    height: 4px;
    margin: 0 8px 3px;
    border-radius: 50%;
    background: var(--cor);
  }
  u {
    border-bottom: 1.5px dashed var(--cor-funda);
    text-decoration: none;
  }
  .age {
    display: flex;
    flex: none;
  }
  @media (hover: hover) {
    /* Por cima do fim da linha: escondidos, não roubam lugar da frase. */
    .age {
      position: absolute;
      inset: 6px 0 6px auto;
      align-items: center;
      border-radius: var(--r);
      padding-left: 28px;
      background: linear-gradient(90deg, transparent, var(--bandeja) 24px);
      opacity: 0;
      transition: opacity 140ms;
    }
    li:hover .age,
    li:focus-within .age {
      opacity: 1;
    }
  }
  @media (max-width: 560px) {
    li:has(.age) {
      flex-wrap: wrap;
    }
    li:has(.age) .usa {
      flex-basis: 100%;
    }
  }
</style>
