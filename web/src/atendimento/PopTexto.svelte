<script lang="ts">
  import type { AreaId } from '../areas/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { semAcento } from '../nucleo/texto';
  import type { Frase } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { modelosDe } from './modelos';

  /** Modelos para começar a folha e frases para o meio do caminho. Passar o mouse mostra o texto antes. */
  interface Props {
    q: 'modelos' | 'frases';
    de: Origem;
    frases: Frase[];
    area: AreaId;
    prontas: { atalho: string; texto: string }[];
    selecao: string;
    temTexto: boolean;
    onfecha: () => void;
    onmodelo: (t: string) => void;
    onfrase: (t: string) => void;
    onmudou: () => Promise<void>;
    /** O que mais se abre daqui, para quem quiser: medidas com a conta pronta, a carteira de vacinas. */
    extras?: { nome: string; faz: () => void }[];
  }
  const { q, de, frases, area, prontas, selecao, temTexto, onfecha, onmodelo, onfrase, onmudou, extras = [] }: Props = $props();
  /** No dedo, o teclado subiria sozinho e taparia a lista: a busca espera o toque. */
  const dedo = matchMedia('(pointer: coarse)').matches;
  const modelos = $derived(modelosDe(area));
  let vendo = $state(0);
  let busca = $state('');
  let novo = $state('');
  let erro = $state('');
  const todas = $derived([...frases, ...prontas.filter((p) => !frases.some((f) => f.atalho === p.atalho)).map((p) => ({ ...p, minha: false }))]);
  const achadas = $derived(todas.filter((f) => semAcento(`${f.atalho} ${f.texto}`).includes(semAcento(busca.replace(/^\//, '')))));
  const atalho = $derived(semAcento(novo).replace(/[^a-z0-9_-]/g, ''));

  async function guarda(): Promise<void> {
    try {
      await pede('PUT', `/frases/${atalho}`, { texto: selecao }, { repete: true });
      await onmudou();
      novo = '';
      avisos.mostra(`Guardada. Digite /${atalho} para usar.`);
    } catch (e) {
      erro = recado(e);
    }
  }
  async function apaga(f: Frase): Promise<void> {
    try {
      await pede('DELETE', `/frases/${f.atalho}`, undefined, { repete: true });
      await onmudou();
      avisos.mostra(`Frase /${f.atalho} apagada`, () => void pede('PUT', `/frases/${f.atalho}`, { texto: f.texto }, { repete: true }).then(onmudou).catch((e) => avisos.ruim(recado(e))));
    } catch (e) {
      erro = recado(e);
    }
  }
</script>

{#if q === 'modelos'}
  <Pop titulo="Modelos" sub={temTexto ? 'Entra embaixo do que você já escreveu.' : 'Um ponto de partida. As lacunas esperam você.'} {de} largura={640} {onfecha}>
    {#snippet children(fecha)}
      <div class="dois">
        <div class="lista">
          {#each modelos as m, i (m.nome)}
            <button class={['item sobe', { sim: i === vendo }]} style:--i={i} data-foco={i === 0 || undefined} onpointerenter={() => (vendo = i)} onfocus={() => (vendo = i)} onclick={() => { fecha(); setTimeout(() => onmodelo(m.texto), 150); }}><b>{m.nome}</b><small>{m.sub}</small></button>
          {/each}
        </div>
        {#if extras.length}<div class="linha extras">{#each extras as x (x.nome)}<button class="bt" onclick={x.faz}>{x.nome}</button>{/each}</div>{/if}
        {#key vendo}<pre class="surge" aria-hidden="true">{modelos[vendo]!.texto}</pre>{/key}
      </div>
    {/snippet}
  </Pop>
{:else}
  <Pop titulo="Frases" sub="No texto, digite / e o nome." {de} largura={420} {onfecha}>
    {#snippet children(fecha)}
      <div class="pilha">
        {#if selecao}
          <form class="nova" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
            <p class="miudo">Guardar o trecho selecionado</p>
            <p class="citado">{selecao}</p>
            <div class="linha"><input class="entrada cresce" aria-label="Nome curto da frase" placeholder="Nome curto" maxlength="30" bind:value={novo} data-foco /><button class="bt tinta" disabled={atalho.length < 2}>Guardar</button></div>
          </form>
        {/if}
        <input class="entrada" type="search" aria-label="Achar frase" placeholder="Achar frase" bind:value={busca} data-foco={selecao || dedo ? undefined : true} />
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <ul class="frs">
          {#each achadas as f, i (f.atalho)}
            <li class="linha sobe" style:--i={Math.min(i, 8)}>
              <button class="item cresce" onclick={() => { fecha(); setTimeout(() => onfrase(f.texto), 150); }}><b>/{f.atalho}</b><small>{f.texto}</small></button>
              {#if f.minha}<button class="bt so solto" aria-label="Apagar /{f.atalho}" onclick={() => apaga(f)}><Icone nome="lixo" /></button>{/if}
            </li>
          {:else}<li class="apoio">Nenhuma com esse nome. Selecione um trecho do texto e volte aqui para guardar.</li>{/each}
        </ul>
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .extras {
    grid-row: 2;
    grid-column: 1 / -1;
  }
  pre {
    margin: 0;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
    font: 400 13px/1.55 Inter, system-ui, sans-serif;
    white-space: pre-wrap;
  }
  .item {
    display: grid;
    align-content: center;
    width: 100%;
    min-height: 46px;
    padding: 8px 12px;
    border-radius: var(--r);
    font-size: 14px;
  }
  .item b {
    font-weight: 600;
  }
  .item small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .item:hover,
  .item.sim {
    background: var(--suave);
  }
  .nova {
    display: grid;
    gap: 8px;
    padding: 14px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .nova .entrada {
    background: var(--papel);
  }
  .citado {
    max-height: 72px;
    overflow: hidden;
    font-size: 13px;
  }
  .frs {
    display: grid;
    margin: 0 -6px;
  }
  @media (max-width: 760px) {
    .dois {
      grid-template-columns: 1fr;
    }
    pre {
      display: none;
    }
  }
</style>
