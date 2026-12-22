<script lang="ts">
  import { onMount } from 'svelte';
  import type { Alguem, Canal, PessoaDaEquipe } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { conversas } from '../nucleo/conversas.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** Conversa nova: com uma pessoa para todos, com um grupo para quem cuida da equipe. */
  const { canal = null, de, onfecha, onabre }: { canal?: Canal | null; de: Origem; onfecha: () => void; onabre: (id: Id) => void } = $props();
  const cuida = $derived(sessao.pode('GerenciarEquipe'));
  let gente = $state.raw<Alguem[]>(conversas.gente);
  // svelte-ignore state_referenced_locally
  let grupo = $state(Boolean(canal));
  // svelte-ignore state_referenced_locally
  let nome = $state(canal?.nome ?? '');
  // svelte-ignore state_referenced_locally
  let dentro = $state<Id[]>(canal?.pessoas.map((p) => p.id) ?? [sessao.eu!.usuario.id]);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => {
    if (sessao.pode('GerenciarUsuarios')) void le<{ itens: PessoaDaEquipe[] }>('/equipe').then((r) => (gente = r.itens.filter((p) => p.ativo)), () => {});
  });
  async function direta(p: Alguem, fecha: () => void): Promise<void> {
    indo = true;
    try {
      const c = await pede<Canal>('POST', '/recados/direta', { usuario_id: p.id });
      await conversas.busca();
      fecha();
      onabre(c.id);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function guarda(fecha: () => void): Promise<void> {
    if (nome.trim().length < 2) return void (erro = 'Dê um nome para a conversa.');
    indo = true;
    erro = '';
    try {
      const c = canal ? await pede<Canal>('PATCH', `/recados/canais/${canal.id}`, { versao: canal.versao, nome: nome.trim(), pessoas: dentro }) : await pede<Canal>('POST', '/recados/canais', { id: uuid7(), nome: nome.trim(), pessoas: dentro }, { repete: true });
      await conversas.busca();
      avisos.mostra(canal ? 'Conversa mudada.' : 'Conversa criada.');
      fecha();
      if (dentro.includes(sessao.eu!.usuario.id)) onabre(c.id);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={canal ? 'Mudar a conversa' : grupo ? 'Conversa em grupo' : 'Falar com quem?'} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if grupo}
        <label class="campo"><span>Nome</span><input class="entrada" maxlength="60" placeholder="Enfermagem da tarde" data-foco bind:value={nome} /></label>
      {/if}
      <ul>
        {#each gente as p, i (p.id)}
          {#if grupo || p.id !== sessao.eu?.usuario.id}
            <li class="sobe" style:--i={Math.min(i, 8)}>
              {#if grupo}<button type="button" role="checkbox" aria-checked={dentro.includes(p.id)} onclick={() => (dentro = dentro.includes(p.id) ? dentro.filter((x) => x !== p.id) : [...dentro, p.id])}><Rosto nome={p.nome} /><span class="cresce">{p.nome}</span>{#if dentro.includes(p.id)}<span class="certo surge"><Icone nome="certo" t={18} /></span>{/if}</button>
              {:else}<button type="button" data-foco={i === 0 || undefined} disabled={indo} onclick={() => direta(p, fecha)}><Rosto nome={p.nome} /><span class="cresce">{p.nome}</span><Icone nome="dir" t={18} /></button>{/if}
            </li>
          {/if}
        {:else}<li class="apoio">Ainda não há mais ninguém para conversar.</li>{/each}
      </ul>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if grupo}<button class="bt tinta todo" disabled={indo || dentro.length < 2} onclick={() => guarda(fecha)}>{canal ? 'Guardar' : `Criar com ${dentro.length} pessoas`}</button>
      {:else if cuida}<button class="bt todo" onclick={() => (grupo = true)}><Icone nome="gente" t={18} />Criar uma conversa em grupo</button>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  ul {
    max-height: 340px;
    margin: 0 -10px;
    overflow: auto;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 44px;
    padding: 4px 10px;
    border-radius: var(--r);
    font-weight: 500;
    text-align: left;
  }
  li button:hover {
    background: var(--nevoa);
  }
  .certo {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--feito);
    color: #fff;
  }
</style>
