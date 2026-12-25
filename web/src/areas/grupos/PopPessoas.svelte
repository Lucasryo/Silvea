<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { plural } from '../../nucleo/texto';
  import type { Id } from '../../nucleo/tipos';
  import AchaPaciente from '../../pecas/AchaPaciente.svelte';
  import Icone from '../../pecas/Icone.svelte';
  import type { Origem } from '../../pecas/lugar';
  import NovoPaciente from '../../pecas/NovoPaciente.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import type { GrupoAberto } from './tipos';

  /** Nome, Enter, próximo nome. A turma entra junta no fim, num passo só, e um Desfazer tira todos. */
  const { g, de, onfecha, onpronto }: { g: GrupoAberto; de: Origem; onfecha: () => void; onpronto: (g: GrupoAberto) => void } = $props();
  let vao = $state.raw<{ id: Id; nome: string }[]>([]);
  let cria = $state<string | null>(null);
  let vez = $state(0);
  let ja = $state('');
  let erro = $state('');
  let indo = $state(false);
  function poe(p: { id: Id; nome: string; nome_social?: string | null }): void {
    const nome = p.nome_social ?? p.nome;
    ja = g.pessoas.some((x) => x.paciente.id === p.id) ? `${nome} já está no grupo.` : vao.some((x) => x.id === p.id) ? `${nome} já está na lista.` : '';
    if (!ja) vao = [{ id: p.id, nome }, ...vao];
    cria = null;
    vez++;
  }
  async function guarda(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = await pede<GrupoAberto>('POST', `/grupos/${g.id}/pessoas`, { ids: vao.map((x) => x.id) }, { repete: true });
      fecha();
      onpronto(r);
      avisos.mostra(vao.length === 1 ? `${vao[0]!.nome} entrou no grupo` : `${plural(vao.length, 'pessoa entrou', 'pessoas entraram')} no grupo`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="gente" titulo="Pôr gente no grupo" sub={g.nome} {de} tipo="centro" largura={440} {onfecha}>
  {#if cria !== null}
    <button class="bt solto volta" onclick={() => (cria = null)}>Voltar</button>
    <NovoPaciente nome={cria} onpronto={poe} />
  {:else}
    {#key vez}<AchaPaciente rotulo="Quem entra" foco onescolhe={(p) => p && poe(p)} onnovo={sessao.pode('EditarPaciente') ? (n) => (cria = n) : undefined} />{/key}
    {#if ja}<p class="miudo" role="status">{ja}</p>{/if}
    {#if vao.length}
      <ul>{#each vao as p (p.id)}<li class="sobe"><span class="cresce">{p.nome}</span><button class="bt solto so" aria-label="Tirar {p.nome} da lista" onclick={() => (vao = vao.filter((x) => x.id !== p.id))}><Icone nome="x" /></button></li>{/each}</ul>
    {:else}<p class="apoio dica">Escreva o começo do nome e dê Enter. Dá para pôr vários antes de guardar.</p>{/if}
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#snippet pe(fecha)}{#if cria === null}<button class="bt tinta" disabled={indo || !vao.length} onclick={() => guarda(fecha)}>{vao.length > 1 ? `Pôr as ${vao.length} no grupo` : 'Pôr no grupo'}</button>{/if}{/snippet}
</Pop>

<style>
  ul {
    margin-top: 14px;
    border-top: 1px solid var(--linha);
  }
  li {
    display: flex;
    align-items: center;
    min-height: 44px;
    border-bottom: 1px solid var(--linha);
    font-weight: 550;
  }
  .dica {
    margin-top: 12px;
  }
  .volta {
    margin: -6px 0 8px -14px;
  }
</style>
