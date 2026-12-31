<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { semAcento } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** O que a pessoa escreve todo dia, chamado por uma barra e uma palavra. */
  interface Frase { atalho: string; texto: string; minha: boolean }
  let v = $state.raw<Frase[]>([]);
  let erro = $state('');
  let pop = $state.raw<{ f: Frase | null; de: Origem } | null>(null);
  let atalho = $state('');
  let texto = $state('');
  let ruim = $state('');
  let campo = $state<HTMLTextAreaElement>();
  const busca = (): Promise<void> => le<{ itens: Frase[] }>('/frases').then((r) => { v = r.itens; erro = ''; }, (e) => void (erro = recado(e)));
  onMount(() => void busca());
  function abre(e: Event, f: Frase | null): void {
    atalho = f?.atalho ?? '';
    texto = f?.texto ?? '';
    ruim = '';
    pop = { f, de: origemDe(e) };
  }
  const poe = (a: string, t: string): Promise<void> => pede<void>('PUT', `/frases/${encodeURIComponent(a)}`, { texto: t }, { repete: true }).then(busca);
  const tira = (a: string): Promise<void> => pede<void>('DELETE', `/frases/${encodeURIComponent(a)}`, undefined, { repete: true }).then(busca);
  const volta = (p: () => Promise<void>) => (): void => void p().catch((e: unknown) => avisos.ruim(recado(e)));
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const f = pop!.f;
    if (!f && v.some((x) => x.minha && x.atalho === atalho)) return void (ruim = `Você já tem /${atalho}. Escolha outra palavra.`);
    try {
      await poe(atalho, texto.trim());
      avisos.mostra(`/${atalho} guardada.`, volta(() => (f?.minha ? poe(f.atalho, f.texto) : tira(atalho))));
      fecha();
    } catch (x) {
      ruim = recado(x);
    }
  }
  async function apaga(f: Frase, fecha: () => void): Promise<void> {
    try {
      await tira(f.atalho);
      avisos.mostra(`/${f.atalho} apagada.`, volta(() => poe(f.atalho, f.texto)));
      fecha();
    } catch (x) {
      ruim = recado(x);
    }
  }
  function lacuna(): void {
    const i = campo!.selectionStart;
    texto = `${texto.slice(0, i)}___${texto.slice(campo!.selectionEnd)}`;
    campo!.focus();
  }
</script>

<Grupo id="frases" titulo="Frases prontas" sub="No atendimento, digite / e a palavra">
  {#snippet acao()}<button class="bt solto" onclick={(e) => abre(e, null)}>Frase nova</button>{/snippet}
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  <ul>{#each v as f (f.atalho)}<li><button onclick={(e) => abre(e, f)}><b>/{f.atalho}</b><span class="corta">{f.texto}</span><small>{f.minha ? 'Sua' : 'Da clínica'}</small></button></li>{:else}{#if !erro}<li class="apoio nada">Nenhuma ainda. Crie a primeira com o que você escreve todo dia.</li>{/if}{/each}</ul>
</Grupo>

{#if pop}
  {const f = $derived(pop.f)}
  <Pop capa="papel" titulo={f ? `/${f.atalho}` : 'Frase nova'} sub={f && !f.minha ? 'É da clínica. Ao mudar, a sua versão vale só para você.' : ''} de={pop.de} largura={480} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
        {#if !f}<label class="campo"><span>Palavra que chama</span><input class="entrada" required maxlength="24" autocomplete="off" data-foco placeholder="retorno" value={atalho} oninput={(e) => { atalho = semAcento(e.currentTarget.value).replace(/[^a-z0-9-]/g, ''); e.currentTarget.value = atalho; }} /></label>{/if}
        <label class="campo"><span>O que ela escreve</span><textarea class="entrada" rows="5" required maxlength="4000" bind:value={texto} bind:this={campo}></textarea></label>
        <button type="button" class="bt solto lac" onclick={lacuna}>Pôr uma lacuna ___<small>No atendimento, F2 pula de uma para outra</small></button>
        {#if ruim}<p class="erro" role="alert">{ruim}</p>{/if}
        {#if !ruim && (!atalho || !texto.trim())}<p class="miudo" role="status">{!atalho ? 'Falta a palavra que chama.' : 'Falta o texto que ela escreve.'}</p>{/if}
        <div class="linha">{#if f?.minha}<button type="button" class="bt critico" onclick={() => apaga(f, fecha)}>Apagar</button>{/if}<button class="bt tinta cresce" disabled={!atalho || !texto.trim() || texto.trim() === f?.texto}>Guardar</button></div>
      </form>
    {/snippet}
  </Pop>
{/if}

<style>
  .nada,
  .erro {
    padding: 14px;
  }
  li button {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 44px;
    padding: 0 14px;
    text-align: left;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li button:hover {
    background: var(--nevoa);
  }
  li b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--link);
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  textarea {
    height: auto;
    padding-block: 12px;
    resize: vertical;
  }
  .lac {
    display: grid;
    justify-items: start;
    justify-self: start;
    gap: 0;
    margin: -8px 0 0 -14px;
    text-align: left;
  }
  @media (max-width: 560px) {
    li button {
      grid-template-columns: 104px minmax(0, 1fr) auto;
      gap: 10px;
    }
  }
</style>
